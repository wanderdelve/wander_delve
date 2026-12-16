//! A lawn with what's being built standing on it as it would in a World, so it's drawn and lit as
//! it is in play.
use crate::editor::scene::Scene;
use std::sync::{
    Arc, LazyLock, Mutex,
    atomic::{AtomicBool, Ordering},
};
use wanderdelve_ground::{
    Biomes, CELL_CORNERS, DrawnTile, PLATE_FT, Placement, Slab, Structure, TILE_CELLS, TILE_FT,
};
use wanderdelve_render::{
    ground::{
        TileSource,
        tiles::{GhostSlab, GhostStructure, PlacedObject},
    },
    objects::{images::Image, pictures::Picture, recipe::Recipe},
};

/// The lawn's only biome, all grass.
static GRASS: LazyLock<Arc<Biomes>> = LazyLock::new(|| {
    let ground = serde_json::json!({ "flat": { "look": "grass", "patch": "meadow", "share": 0.3 } });
    let grass = serde_json::json!({ "name": "lawn", "ground": ground });
    Arc::new(Biomes::of(vec![(0, grass)]).expect("the lawn's biome"))
});

/// How many tiles the lawn reaches each way from the middle.
const TILES: std::ops::Range<i64> = -2..2;

/// What stands on the lawn, its catalogue holding the kinds of object used, and what's only shown
/// on it, as something about to be put down is.
pub(in super::super) struct Lawn {
    stands: Scene,
    ghosts: Mutex<Option<Scene>>,
    /// Whether the ghost objects, structures and slabs are to be drawn again.
    changed: [AtomicBool; 3],
}

impl Lawn {
    pub fn new(stands: Scene) -> Self {
        Self {
            stands,
            ghosts: Mutex::default(),
            changed: Default::default(),
        }
    }

    /// Shows what's `made`, in place of what was shown before.
    pub fn ghost(&self, made: super::Made) {
        *self.ghosts.lock().unwrap() = Some(made.ghosts());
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
            biomes: GRASS.clone(),
            heights: vec![0.; CELL_CORNERS * CELL_CORNERS],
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

    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.)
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

#[cfg(test)]
mod tests {
    use super::super::{Kind, Preview, Value, json, walk::Walk};
    use wanderdelve_edit::catalog::Catalog;
    use wanderdelve_render::{Camera, Gpu, Offscreen, Renderer, ground::TileSource, sky::Sky};

    /// A package among the stock ones, with a themed house in it, and the house.
    fn house() -> (tempfile::TempDir, Catalog, Value) {
        let dir = tempfile::tempdir().unwrap();
        let mut manifest = wanderdelve_source::Manifest::new("workshop", "Workshop");
        manifest.dependencies.push(wanderdelve_source::Dependency {
            slug: "stock-structures".into(),
            version: Some("0.1.0".parse().unwrap()),
            hash: None,
        });
        manifest.dependencies.push(wanderdelve_source::Dependency {
            slug: "stock-objects".into(),
            version: Some("0.3.0".parse().unwrap()),
            hash: None,
        });
        wanderdelve_source::Package::new(manifest)
            .write(dir.path())
            .unwrap();
        let mut c = Catalog::open(dir.path()).unwrap();
        let stock = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/packages");
        c.read_among(&[stock]).unwrap();
        let looks = wanderdelve_ground::StructureLooks::of(c.set().unwrap(), c.slug());
        assert!(looks.themes.contains_key("stock-structures:timber"));
        let made = c
            .add_definition(Kind::Structure, "House", &Default::default())
            .unwrap();
        let id = made["id"].as_str().unwrap().to_owned();
        let mut plan = Value::Object(c.definition(Kind::Structure, &id).unwrap());
        plan["theme"] = json!("stock-structures:timber");
        plan["floors"][0]["lights"] = json!([
            {"kind": "brazier", "at": [5, -14], "up": 0},
            {"kind": "brazier", "at": [6, 6], "up": 0}]);
        (dir, c, plan)
    }

    fn built(c: &mut Catalog, plan: &Value, walking: bool) -> Preview {
        let mut p = Preview {
            zoom: 1.,
            angle: 0.45,
            elevation: 0.4,
            walking,
            ..Default::default()
        };
        p.build(c, Kind::Structure, plan).unwrap();
        p
    }

    #[test]
    fn a_plan_stands_on_the_lawn_with_its_objects_and_all_of_it_in_view() {
        let (_dir, mut c, mut plan) = house();
        let chest = json!({"pieces": [{"type": "box", "at": [0, 0, 0], "size": [4, 3, 2], "color": 0}]});
        let chest = c
            .add_definition(Kind::Object, "Chest", chest.as_object().unwrap())
            .unwrap();
        let id = chest["id"].as_str().unwrap();
        plan["floors"][0]["objects"] = json!([{"type": id, "at": [-3, -9], "yaw": 0, "scale": 2}]);
        let p = built(&mut c, &plan, false);
        let lawn = &p.scene.as_ref().unwrap().lawn;
        assert_eq!(lawn.plate_structures(0, 0).len(), 1);
        assert!(lawn.plate_structures(1, 0).is_empty());
        let objects = lawn.placed_objects(-1, -1);
        assert_eq!((objects.len(), objects[0].at), (1, [-3., 0., -9.]));
        assert!(
            lawn.object_recipe(&format!("workshop:{id}")).is_some(),
            "though it's not saved"
        );
        assert!(lawn.tile(0, 0).is_some() && lawn.tile(9, 0).is_none());
        let camera = p.orbit();
        assert!(camera.at.y > 5., "it's seen from above: {:?}", camera.at);
        for corner in [[-10., 0., 0.], [10., 12., -20.], [-10., 12., -20.], [10., 0., 0.]] {
            let seen = camera.to_screen(glam::Vec3::from(corner)).unwrap();
            assert!(seen.abs().max_element() < 1., "{corner:?} at {seen:?}");
        }
    }

    #[test]
    #[ignore = "needs a GPU; run by hand to look the previews over"]
    fn pictures_of_a_plan_on_the_lawn() {
        let (_dir, mut c, plan) = house();
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
        std::fs::create_dir_all(&dir).unwrap();
        let gpu = Gpu::headless().unwrap();
        let picture = |p: &Preview, mut camera: Camera, name: &str| {
            let mut renderer = Renderer::new(&gpu);
            renderer.sky = match p.night {
                true => Sky::at(&super::super::sky_at(super::super::MIDNIGHT)),
                false => Sky::day(),
            };
            renderer.ground = Some(p.scene.as_ref().unwrap().lawn.clone());
            camera.aspect = 1.5;
            renderer.settle(&gpu, &camera);
            let shot = Offscreen::new(&gpu, 720, 480);
            renderer.draw(&gpu, &camera, &shot.view(), (720, 480));
            shot.read(&gpu)
                .save(dir.join(format!("build-{name}.png")))
                .unwrap();
        };
        let mut p = built(&mut c, &plan, true);
        picture(&p, p.orbit(), "day");
        p.night = true;
        picture(&p, p.orbit(), "night");
        picture(&p, p.walk.as_ref().map(Walk::camera).unwrap(), "walk");

        // A fireplace set into a wall, and marks put on it.
        let mut plan = plan;
        plan["floors"][0]["lights"] = json!([]);
        plan["floors"][0]["walls"][0]["thickness"] = json!(0.5);
        plan["floors"][0]["objects"] = json!([
            {"type": "stock-objects:b1b2tcrz", "at": [6, -0.9], "yaw": std::f64::consts::PI, "scale": 1}]);
        plan["floors"][0]["walls"][0]["marks"] = json!([
            {"kind": "fresco", "side": "right", "along": 13.6, "up": 5.5, "width": 5, "height": 3},
            {"kind": "blood", "side": "right", "along": 1, "up": 2, "width": 4, "height": 4}]);
        let p = built(&mut c, &plan, false);
        let camera = Camera {
            at: glam::Vec3::new(3., 6., 18.),
            heading: 185.,
            tilt: -6.,
            ..p.orbit()
        };
        picture(&p, camera, "marks");
    }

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
}
