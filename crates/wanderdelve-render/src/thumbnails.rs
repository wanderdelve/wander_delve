//! Small pictures of one object each, for the editor's libraries to pick from: the object alone
//! against the sky, seen from a little above, framed by its size.

use std::sync::Arc;

use glam::Vec3;
use wanderdelve_ground::DrawnTile;

use crate::ground::TileSource;
use crate::ground::tiles::PlacedObject;
use crate::objects::Catalogue;
use crate::objects::images::Image;
use crate::objects::pictures::Picture;
use crate::objects::recipe::Recipe;
use crate::{Camera, Gpu, Offscreen, Renderer};

/// Draws thumbnails, `px` pixels square, keeping its renderer from one to the next.
pub struct Thumbnailer {
    renderer: Renderer,
    picture: Offscreen,
    px: u32,
}

/// One object standing at the middle of nothing.
struct One {
    catalogue: Arc<Catalogue>,
    object: PlacedObject,
}

impl TileSource for One {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<DrawnTile> {
        None
    }

    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        if (tx, tz) == (0, 0) {
            vec![self.object.clone()]
        } else {
            Vec::new()
        }
    }

    fn object_recipe(&self, kind: &str) -> Option<Arc<Recipe>> {
        self.catalogue.recipes.get(kind).cloned()
    }

    fn object_set(&self, name: &str) -> Vec<String> {
        self.catalogue.sets.get(name).cloned().unwrap_or_default()
    }

    fn object_image(&self, id: &str) -> Option<Arc<Image>> {
        self.catalogue.images.get(id).cloned()
    }

    fn object_picture(&self, key: &str) -> Option<Arc<Picture>> {
        self.catalogue.pictures.get(key).cloned()
    }
}

impl Thumbnailer {
    pub fn new(gpu: &Gpu, px: u32) -> Thumbnailer {
        let mut renderer = Renderer::new(gpu);
        renderer.fogged = false;
        Thumbnailer {
            renderer,
            picture: Offscreen::new(gpu, px, px),
            px,
        }
    }

    /// A picture of object `kind` from `catalogue`, `height` ft tall and reaching `reach` ft from
    /// its middle, waiting till it's drawn.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        catalogue: Arc<Catalogue>,
        kind: &str,
        height: f64,
        reach: f64,
    ) -> image::RgbaImage {
        // Its middle a little in from the tile's corner, so the tile it stands in is the one asked
        // for.
        let middle = [16.0, 16.0];
        self.renderer.ground = Some(Arc::new(One {
            catalogue,
            object: PlacedObject {
                kind: kind.to_string(),
                at: [middle[0], 0.0, middle[1]],
                yaw: 0.6,
                tilt: 0.0,
                spin: 0.0,
                scale: 1.0,
                height,
                looks: None,
                night: None,
                only_for: None,
            },
        }));
        let size = height.max(reach * 2.0).max(1.0) as f32;
        let mut camera = Camera {
            at: Vec3::ZERO,
            heading: 35.0,
            tilt: -20.0,
            fov: 30.0,
            aspect: 1.0,
        };
        // Far enough that the whole of it fits the view, with a little room round.
        let away = size * 0.62 / (camera.fov / 2.0).to_radians().tan() + reach as f32;
        let aim = Vec3::new(middle[0] as f32, height as f32 / 2.0, middle[1] as f32);
        camera.at = aim - camera.forward() * away;
        self.renderer.settle(gpu, &camera);
        self.renderer
            .draw(gpu, &camera, &self.picture.view(), (self.px, self.px));
        self.picture.read(gpu)
    }
}

impl Thumbnailer {
    /// A picture of `scene`, the same source from one call to the next so it's made once, seen from
    /// a little above heading `heading` degrees, framed round `aim` to fit `size` ft across.
    pub fn draw_scene(
        &mut self,
        gpu: &Gpu,
        scene: crate::ground::loader::Shared,
        aim: [f32; 3],
        size: f32,
        heading: f32,
    ) -> image::RgbaImage {
        let same = self
            .renderer
            .ground
            .as_ref()
            .is_some_and(|g| Arc::ptr_eq(g, &scene));
        if !same {
            self.renderer.ground = Some(scene);
        }
        let mut camera = Camera {
            at: Vec3::ZERO,
            heading,
            tilt: -25.0,
            fov: 30.0,
            aspect: 1.0,
        };
        let away = size.max(1.0) * 0.62 / (camera.fov / 2.0).to_radians().tan();
        let aim = Vec3::from(aim);
        camera.at = aim - camera.forward() * away;
        self.renderer.settle(gpu, &camera);
        self.renderer
            .draw(gpu, &camera, &self.picture.view(), (self.px, self.px));
        self.picture.read(gpu)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::Thumbnailer;
    use crate::Gpu;
    use crate::objects::Catalogue;

    #[test]
    #[ignore = "needs a GPU"]
    fn a_thumbnail_shows_the_object_filling_its_middle_against_the_sky() {
        let gpu = Gpu::headless().unwrap();
        let recipe = serde_json::from_value(serde_json::json!({
            "palette": [{"color": "#c04040"}],
            "pieces": [{"type": "cylinder", "size": [3.0, 6.0, 3.0], "at": [0.0, 3.0, 0.0], "turn": [0, 0, 0], "color": 0}]
        }))
        .unwrap();
        let mut catalogue = Catalogue::default();
        catalogue.recipes.insert("own:post".into(), Arc::new(recipe));
        let mut thumbs = Thumbnailer::new(&gpu, 64);
        let picture = thumbs.draw(&gpu, Arc::new(catalogue), "own:post", 6.0, 1.5);
        let red = |x: u32, y: u32| {
            let p = picture.get_pixel(x, y).0;
            p[0] > p[2] + 30
        };
        assert!(
            red(32, 32),
            "the post in the middle: {:?}",
            picture.get_pixel(32, 32)
        );
        assert!(!red(2, 2) && !red(61, 61), "sky round it");
        let missing = thumbs.draw(&gpu, Arc::new(Catalogue::default()), "own:none", 6.0, 1.5);
        assert!(
            !missing.enumerate_pixels().any(|(_, _, p)| p.0[0] > p.0[2] + 30),
            "nothing drawn"
        );
    }

    /// A red box shown as a ghost at the middle of nothing.
    struct Boxed;

    impl crate::ground::TileSource for Boxed {
        fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
            None
        }
        fn ghost_objects(&self) -> Vec<crate::ground::tiles::PlacedObject> {
            vec![crate::ground::tiles::PlacedObject {
                kind: "box".into(),
                at: [0.0, 0.0, 0.0],
                yaw: 0.0,
                tilt: 0.0,
                spin: 0.0,
                scale: 1.0,
                height: 4.0,
                looks: None,
                night: None,
                only_for: None,
            }]
        }
        fn object_recipe(&self, kind: &str) -> Option<Arc<crate::objects::recipe::Recipe>> {
            let red = br##"{"palette": [{"color": "#ff0000"}], "pieces": [{"type": "box", "size": [8, 4, 8], "at": [0, 2, 0]}]}"##;
            (kind == "box").then(|| Arc::new(crate::objects::recipe::Recipe::parse(red).unwrap()))
        }
    }

    #[test]
    #[ignore = "needs a GPU"]
    fn a_scene_is_drawn_from_each_side_as_it_turns() {
        let gpu = Gpu::headless().unwrap();
        let mut thumbs = Thumbnailer::new(&gpu, 64);
        let scene: crate::ground::loader::Shared = Arc::new(Boxed);
        for heading in [0.0, 120.0, 240.0] {
            let picture = thumbs.draw_scene(&gpu, scene.clone(), [0.0, 2.0, 0.0], 12.0, heading);
            let p = picture.get_pixel(32, 32).0;
            assert!(p[0] > p[2] + 60, "the box in the middle from {heading}: {p:?}");
            assert!(
                picture.get_pixel(2, 2).0[2] > picture.get_pixel(2, 2).0[0],
                "sky round it"
            );
        }
    }
}
