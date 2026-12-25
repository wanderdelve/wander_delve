//! A lawn with what's being built standing on it as it would in a World, so it's drawn and lit as
//! it is in play.
use std::sync::{
    Arc, LazyLock, Mutex,
    atomic::{AtomicBool, Ordering},
};

use serde_json::{Value, json};
use wanderdelve_ground::{
    Biomes, CELL_CORNERS, CELL_FT, DrawnTile, PLATE_FT, PlacedStructure, Placement, Slab, Structure,
    StructureLooks, TILE_CELLS, TILE_FT,
};
use wanderdelve_render::{
    ground::{
        TileSource,
        tiles::{GhostSlab, GhostStructure, PlacedObject},
    },
    objects::{Catalogue, images::Image, lofi::lofi_recipe, pictures::Picture, recipe::Recipe},
};

use crate::catalog::Catalog;
use crate::catalog_definitions::Fields;
use crate::catalog_structures::read_plan;
use crate::images;
use crate::json::text as word;
use crate::scene::{Scene, framing};
use crate::slab_shapes::SlabShape;
use crate::template_parts::Part;

/// The lawn's usual biome, all grass.
static GRASS: LazyLock<Arc<Biomes>> = LazyLock::new(|| {
    let ground = serde_json::json!({ "flat": { "look": "grass", "patch": "meadow", "share": 0.3 } });
    let grass = serde_json::json!({ "name": "lawn", "ground": ground });
    Arc::new(Biomes::of(vec![(0, grass)]).expect("the lawn's biome"))
});

/// A biome all of one stock ground look, such as `rock` or `ash`, to stand things on in place of
/// grass. Refuses a look the stock grounds don't have.
pub fn bare(look: &str) -> Result<Arc<Biomes>, String> {
    if wanderdelve_render::looks::LOOKS.id(look).is_none() {
        let names = wanderdelve_render::looks::LOOKS.names.join(", ");
        return Err(format!("there's no ground look {look}: give one of {names}"));
    }
    let ground = serde_json::json!({ "flat": { "look": look } });
    let biome = serde_json::json!({ "name": "lawn", "ground": ground });
    Biomes::of(vec![(0, biome)]).map(Arc::new)
}

/// How many tiles the lawn reaches each way from the middle.
const TILES: std::ops::Range<i64> = -2..2;

/// What stands on the lawn, its catalogue holding the kinds of object used, and what's only shown
/// on it, as something about to be put down is.
pub struct Lawn {
    stands: Scene,
    /// What the ground's made of, grass unless `on` says otherwise.
    biomes: Arc<Biomes>,
    /// How far the ground rises a foot east, and the x it's at 0 at.
    slope: f64,
    level_x: f64,
    ghosts: Mutex<Option<Scene>>,
    /// Whether the ghost objects, structures and slabs are to be drawn again.
    changed: [AtomicBool; 3],
}

impl Lawn {
    pub fn new(stands: Scene) -> Self {
        Self {
            stands,
            biomes: GRASS.clone(),
            slope: 0.0,
            level_x: 0.0,
            ghosts: Mutex::default(),
            changed: Default::default(),
        }
    }

    /// The lawn with its ground made of `biomes` in place of grass.
    pub fn on(self, biomes: Arc<Biomes>) -> Self {
        Self { biomes, ..self }
    }

    /// The lawn sloping up `degrees` toward the east, at its usual height where x is `level_x`.
    pub fn sloped(self, degrees: f64, level_x: f64) -> Self {
        Self {
            slope: degrees.to_radians().tan(),
            level_x,
            ..self
        }
    }

    /// Shows what's in `scene`, in place of what was shown before.
    pub fn ghost(&self, scene: Scene) {
        *self.ghosts.lock().unwrap() = Some(scene);
        for changed in &self.changed {
            changed.store(true, Ordering::Relaxed);
        }
    }

    fn ghosts<T>(&self, of: impl FnOnce(&Scene) -> Vec<T>) -> Vec<T> {
        self.ghosts.lock().unwrap().as_ref().map_or_else(Vec::new, of)
    }
}

/// Whether a place is in square (i, j), `side` ft across.
fn within([x, z]: [f64; 2], (i, j): (i64, i64), side: f64) -> bool {
    ((x / side).floor() as i64, (z / side).floor() as i64) == (i, j)
}

impl TileSource for Lawn {
    fn tile(&self, tx: i64, tz: i64) -> Option<DrawnTile> {
        (TILES.contains(&tx) && TILES.contains(&tz)).then(|| DrawnTile {
            biomes: self.biomes.clone(),
            heights: (0..CELL_CORNERS * CELL_CORNERS)
                .map(|k| {
                    let x = tx as f64 * TILE_FT + (k % CELL_CORNERS) as f64 * CELL_FT;
                    (self.slope * (x - self.level_x)) as f32
                })
                .collect(),
            terrain: vec![0; TILE_CELLS * TILE_CELLS],
            level: None,
            kind: vec![],
            flow: None,
            paint: None,
            mouth: None,
            road: None,
            ways: None,
        })
    }

    fn ground_height(&self, x: f64, _z: f64) -> Option<f64> {
        Some(self.slope * (x - self.level_x))
    }

    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        let here = |o: &&PlacedObject| within([o.at[0], o.at[2]], (tx, tz), TILE_FT);
        self.stands.objects.iter().filter(here).cloned().collect()
    }

    fn plate_structures(&self, px: i64, pz: i64) -> Vec<(Placement, Arc<Structure>)> {
        let all = self.stands.structures.iter();
        all.filter(|s| within([s.placement.at[0], s.placement.at[2]], (px, pz), PLATE_FT))
            .map(|s| (s.placement.clone(), s.plan.clone()))
            .collect()
    }

    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<Slab> {
        // A template's slabs are all near its middle, so they go together.
        match (px, pz) {
            (0, 0) => self.stands.slabs.iter().map(|s| s.slab.clone()).collect(),
            _ => vec![],
        }
    }

    fn ghost_objects(&self) -> Vec<PlacedObject> {
        self.ghosts(Scene::ghost_objects)
    }

    fn ghosts_changed(&self) -> bool {
        self.changed[0].swap(false, Ordering::Relaxed)
    }

    fn ghost_structures(&self) -> Vec<GhostStructure> {
        self.ghosts(Scene::ghost_structures)
    }

    fn ghost_structures_changed(&self) -> bool {
        self.changed[1].swap(false, Ordering::Relaxed)
    }

    fn ghost_slabs(&self) -> Vec<GhostSlab> {
        self.ghosts(Scene::ghost_slabs)
    }

    fn ghost_slabs_changed(&self) -> bool {
        self.changed[2].swap(false, Ordering::Relaxed)
    }

    fn object_recipe(&self, kind: &str) -> Option<Arc<Recipe>> {
        let stands = self.stands.object_recipe(kind);
        stands.or_else(|| self.ghosts.lock().unwrap().as_ref()?.object_recipe(kind))
    }

    fn object_set(&self, name: &str) -> Vec<String> {
        self.stands.object_set(name)
    }

    fn object_image(&self, id: &str) -> Option<Arc<Image>> {
        self.stands.object_image(id)
    }

    fn object_picture(&self, key: &str) -> Option<Arc<Picture>> {
        self.stands.object_picture(key)
    }
}

/// What a part takes up, to be picked by.
pub enum Solid {
    Object { foot: [f64; 3], reach: f64, height: f64 },
    Structure(Box<PlacedStructure>),
    Slab(Box<SlabShape>),
}

/// What's being built, gathered to stand on the lawn.
pub struct Made {
    slug: String,
    scene: Scene,
    solids: Vec<(Part, Solid)>,
    catalogue: Catalogue,
    /// Places that have to be in view, feet.
    points: Vec<[f64; 3]>,
    /// Whether objects are as they're drawn from afar.
    far: bool,
}

impl Made {
    /// Nothing yet, in package `c`, whose packages hold `kept`, with the images `c` has changed.
    /// Objects are drawn as from afar if `far`.
    pub fn new(c: &Catalog, kept: &Catalogue, far: bool) -> Self {
        let mut catalogue = kept.clone();
        for (id, image) in c.changed_images() {
            match image.and_then(|r| images::drawn(&json!(r))) {
                Some(image) => catalogue.images.insert(id.to_owned(), Arc::new(image)),
                None => catalogue.images.remove(id),
            };
        }
        Self {
            slug: c.slug().to_owned(),
            scene: Scene {
                catalogue: Arc::default(),
                objects: vec![],
                structures: vec![],
                slabs: vec![],
            },
            solids: vec![],
            catalogue,
            points: vec![],
            far,
        }
    }

    /// The kinds of object there are to stand on it, and the images they wear.
    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    /// What the parts of the template in it take up.
    pub fn take_solids(&mut self) -> Vec<(Part, Solid)> {
        std::mem::take(&mut self.solids)
    }

    /// Stands object `record` at `at`, known by `kind`. A repeating one stands as `repeated` makes
    /// it.
    pub fn object(
        &mut self,
        kind: &str,
        record: &Value,
        at: [f64; 3],
        yaw: f64,
        scale: f64,
    ) -> Result<Solid, String> {
        let mut recipe: Recipe = serde_json::from_value(record.clone()).map_err(|e| e.to_string())?;
        if self.far
            && let Some(low) = lofi_recipe(&recipe)
        {
            recipe = low;
        }
        let height = num(&record["height"]);
        let f = &record["footprint"];
        let wide = [&f["rect"][0], &f["rect"][1], &f["circle"]].map(num);
        let wide = wide.into_iter().fold(0.5, f64::max);
        let reach = wide.max(height / 2.) * scale;
        self.points.push([at[0] - reach, at[1], at[2] - reach]);
        self.points
            .push([at[0] + reach, at[1] + height * scale, at[2] + reach]);
        self.catalogue.recipes.insert(kind.to_owned(), Arc::new(recipe));
        self.scene.objects.push(PlacedObject {
            kind: kind.to_owned(),
            at,
            yaw,
            tilt: 0.0,
            spin: 0.0,
            scale,
            height,
            looks: None,
            night: None,
            only_for: None,
        });
        Ok(Solid::Object {
            foot: at,
            reach: wide * scale,
            height: (height * scale).max(1.),
        })
    }

    /// Stands the object the packages know by `name` at `at`, as it is now, saved or not.
    fn named(
        &mut self,
        c: &Catalog,
        name: &str,
        at: [f64; 3],
        yaw: f64,
        scale: f64,
    ) -> Result<Solid, String> {
        let (slug, id) = wanderdelve_source::names::split(&self.slug, name);
        let kind = format!("{slug}:{id}");
        self.object(&kind, &Value::Object(c.built_object(name)?), at, yaw, scale)
    }

    /// Stands the structure in `row` at `at`, turned `turn` degrees, with its objects.
    pub fn plan(
        &mut self,
        c: &Catalog,
        row: &Fields,
        at: [f64; 3],
        turn: f64,
    ) -> Result<PlacedStructure, String> {
        let mut plan = read_plan(row)?;
        plan.wear(c.set().map(|set| StructureLooks::of(set, c.slug())));
        let (s, cos) = turn.to_radians().sin_cos();
        for floor in &mut plan.floors {
            for o in &mut floor.objects {
                let [x, z] = o.at;
                let there = [
                    at[0] + x * cos - z * s,
                    at[1] + floor.y + o.up,
                    at[2] + x * s + z * cos,
                ];
                // One that isn't in these packages is only left out: the plan's still shown.
                let _ = self.named(c, &o.kind, there, o.yaw - turn.to_radians(), o.scale);
                // As what's drawn is known, to find its holes by.
                o.kind = wanderdelve_source::names::qualify(&self.slug, &o.kind);
            }
        }
        let stood = wanderdelve_ground::place(Arc::new(wanderdelve_ground::prepare(&plan)), at, turn);
        if let Some((middle, radius)) = stood.sphere() {
            self.points.push(middle.map(|v| v - radius * 0.7));
            self.points.push(middle.map(|v| v + radius * 0.7));
        }
        self.scene.structures.push(GhostStructure {
            placement: Placement {
                id: format!("built {}", self.scene.structures.len()),
                structure: word(&json!(row), "id").to_owned(),
                at,
                turn,
                tiles: vec![],
            },
            plan: Arc::new(plan),
            clash: false,
        });
        Ok(stood)
    }

    /// Stands template `v`'s parts. Gives what's wrong with those that can't be shown.
    pub fn template(&mut self, c: &mut Catalog, v: &Value) -> Vec<String> {
        let mut missing = vec![];
        let each = |key: &str| {
            v[key]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .enumerate()
        };
        for (k, o) in each("objects") {
            let at = [num(&o["at"][0]), num(&o["y"]), num(&o["at"][1])];
            let scale = o["scale"].as_f64().unwrap_or(1.);
            match self.named(c, word(&o, "type"), at, num(&o["yaw"]), scale) {
                Ok(solid) => self.solids.push((Part::Object(k), solid)),
                Err(why) => missing.push(why),
            }
        }
        for (k, s) in each("structures") {
            let name = word(&s, "structure");
            let at = [0, 1, 2].map(|k| num(&s["at"][k]));
            let plan = c
                .named("structures", name)
                .ok_or_else(|| format!("no structure {name}"));
            match plan.and_then(|plan| self.plan(c, &plan, at, num(&s["turn"]))) {
                Ok(stood) => self
                    .solids
                    .push((Part::Structure(k), Solid::Structure(Box::new(stood)))),
                Err(why) => missing.push(why),
            }
        }
        for (k, s) in each("slabs") {
            let shape = serde_json::from_value::<SlabShape>(s.clone()).map_err(|e| e.to_string());
            match self.slab(&s).and(shape) {
                Ok(shape) => self.solids.push((Part::Slab(k), Solid::Slab(Box::new(shape)))),
                Err(why) => missing.push(why),
            }
        }
        missing
    }

    fn slab(&mut self, s: &Value) -> Result<(), String> {
        let slab = Slab::read(s.clone()).map_err(|e| e.to_string())?;
        let mut corners = vec![];
        wanderdelve_render::slabs::mesh::slab_mesh(&slab, 0, 1., None, &mut corners);
        self.points.extend(corners.iter().map(|c| c.at.map(f64::from)));
        self.scene.slabs.push(GhostSlab { slab, wrong: false });
        Ok(())
    }

    /// It all, to be shown on a lawn and not put there.
    pub fn ghosts(mut self) -> Scene {
        self.scene.catalogue = Arc::new(self.catalogue);
        self.scene
    }

    /// It all on the lawn, as scene `n`, where to aim to see it, and how far across it is, feet.
    pub fn lawn(mut self, n: u64) -> (Lawn, [f32; 3], f32) {
        for s in &mut self.scene.structures {
            s.placement.structure = format!("{} {n}", s.placement.structure);
        }
        self.scene.catalogue = Arc::new(self.catalogue);
        let (aim, size) = framing(&self.points);
        (Lawn::new(self.scene), aim, size)
    }
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}

/// Object definition `record` with `segments` segments: its pieces repeated a step apart as a
/// placement's would be, its height raised by each step up past the first, and its footprint's
/// rect grown to hold every segment, for framing. As it is for one, or for an object without a step.
pub fn repeated(record: &Value, segments: u16) -> Value {
    let Some(step) = record["step"]
        .as_array()
        .map(|s| s.iter().map(num).collect::<Vec<f64>>())
    else {
        return record.clone();
    };
    if segments <= 1 || step.len() != 3 {
        return record.clone();
    }
    let n = usize::from(segments);
    let moved = |p: &Value, k: usize| {
        let mut p = p.clone();
        if let Some(at) = p["at"].as_array_mut() {
            for (v, by) in at.iter_mut().zip(&step) {
                *v = serde_json::json!(num(v) + by * k as f64);
            }
        }
        p
    };
    let pieces: Vec<Value> = record["pieces"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| match p["repeat"].as_str() {
            Some("each") => (0..n).map(|k| moved(p, k)).collect(),
            Some("end") => vec![moved(p, n - 1)],
            _ => vec![p.clone()],
        })
        .collect();
    let mut out = record.clone();
    out["pieces"] = Value::Array(pieces);
    let more = (n - 1) as f64;
    out["height"] = serde_json::json!(num(&record["height"]) + step[1].max(0.0) * more);
    let far = 2.0 * step[0].hypot(step[2]) * more;
    let f = &record["footprint"];
    let wide = [&f["rect"][0], &f["rect"][1], &f["circle"]]
        .map(num)
        .into_iter()
        .fold(0.5, f64::max);
    out["footprint"] = serde_json::json!({"rect": [wide + far, wide + far]});
    out
}

#[cfg(test)]
mod tests {
    use wanderdelve_render::ground::TileSource;

    #[test]
    fn the_lawns_all_grass() {
        let tile = super::Lawn::new(Default::default()).tile(0, 0).unwrap();
        let paint = wanderdelve_render::ground::features::paint_of(&tile, |_, _| None);
        let id = |look| wanderdelve_render::looks::LOOKS.id(look).unwrap();
        for chunk in &paint.chunks {
            assert!(chunk.looks.contains(&id("grass")), "{:?}", chunk.looks);
            assert!(
                chunk
                    .looks
                    .iter()
                    .all(|l| [id("grass"), id("meadow")].contains(l))
            );
        }
    }

    #[test]
    fn a_lawn_can_be_all_of_another_look() {
        let rock = super::bare("rock").unwrap();
        let tile = super::Lawn::new(Default::default()).on(rock).tile(0, 0).unwrap();
        let paint = wanderdelve_render::ground::features::paint_of(&tile, |_, _| None);
        let rock = wanderdelve_render::looks::LOOKS.id("rock").unwrap();
        assert!(
            paint.chunks.iter().all(|c| c.looks[0] == rock),
            "{:?}",
            paint.chunks[0].looks
        );
    }

    #[test]
    fn a_lawn_can_slope_up_to_the_east_level_where_its_told() {
        let lawn = super::Lawn::new(Default::default()).sloped(45.0, 2.0);
        let at = |x: f64| lawn.ground_height(x, 3.0).unwrap();
        assert!(at(2.0).abs() < 1e-9);
        assert!((at(12.0) - 10.0).abs() < 1e-6 && (at(-2.0) + 4.0).abs() < 1e-6);
        let tile = lawn.tile(1, 0).unwrap();
        let x = |k: usize| super::TILE_FT + (k % super::CELL_CORNERS) as f64 * super::CELL_FT - 2.0;
        for k in [0, 5, super::CELL_CORNERS * 3 + 7] {
            assert!((f64::from(tile.heights[k]) - x(k)).abs() < 1e-3, "corner {k}");
        }
    }

    #[test]
    fn a_lawn_refuses_a_look_the_stock_grounds_lack() {
        let err = super::bare("custard").unwrap_err();
        assert!(err.contains("no ground look custard"), "{err}");
    }
}
