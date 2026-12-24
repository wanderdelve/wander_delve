//! Worlds for tests: the fixture World in `testdata/packages` (`wanderdelve_source::testing`), played
//! as it is or with trees and objects placed into a copy of it.

use std::sync::Arc;

use tempfile::TempDir;
use wanderdelve_source::testing::{self, FIXTURE};
pub(crate) use wanderdelve_source::testing::{bare, own_kind, own_object, set_setting};
use wanderdelve_source::{Package, Placement};
use wanderdelve_world::source::Source;

use crate::Ground;

/// A path under the shared testdata.
pub(crate) fn testdata(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata")
        .join(name)
}

/// The fixture World's ground, played where it is.
pub(crate) fn fixture_ground() -> Ground {
    let source = Source::package(testing::fixture_set(), FIXTURE).unwrap();
    Ground::of(Arc::new(source), "main")
}

/// The fixture World, to change and play with `ground_with`.
pub(crate) fn fixture() -> Package {
    testing::fixture()
}

/// World `world`'s main Land's ground, the World written into a temp dir that goes when the first
/// is dropped.
pub(crate) fn ground_with(world: &mut Package) -> (TempDir, Ground) {
    let (dir, _, set) = testing::set_with(world);
    let source = Source::package(set, &world.manifest.slug).unwrap();
    (dir, Ground::of(Arc::new(source), "main"))
}

/// The fixture World's ground's height, as the old client's script that made it had it.
pub(crate) fn height_at_fixture(x: f64, z: f64) -> f64 {
    let mut h = 20.0 + 15.0 * (x / 180.0).sin() + 10.0 * (z / 140.0).cos();
    if x > 600.0 {
        h += ((x - 600.0) * 3.0).min(60.0);
    }
    let d = (x - 300.0).hypot(z - 300.0);
    if d < 110.0 {
        h -= 25.0 * (1.0 - d / 110.0);
    }
    (h * 4.0 + 0.5).floor() / 4.0 // as JavaScript rounds
}

pub(crate) fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// A tree or object placed by hand. y, when it's given, is the height it stands at; without it, it
/// stands on the ground.
#[derive(Debug, Clone, Default)]
pub(crate) struct Object {
    pub(crate) kind: String,
    pub(crate) x: f64,
    pub(crate) z: f64,
    pub(crate) y: Option<f64>,
    /// Radians.
    pub(crate) yaw: f64,
    /// Degrees, as a placement has them.
    pub(crate) tilt: f64,
    pub(crate) spin: f64,
    pub(crate) scale: f64,
    /// How many segments, 0 for one.
    pub(crate) segments: u16,
    /// For a ladder, where it puts you at each end, in place of its kind's.
    pub(crate) spots: Option<wanderdelve_source::placements::Spots>,
    /// With settings of its own, its id, 8 characters, and its settings' JSON.
    pub(crate) id: String,
    pub(crate) settings: String,
}

impl Object {
    fn placement(&self) -> Placement {
        let quarter = |v: f64| (v * 4.0).round() / 4.0;
        let mut p = Placement::new(&self.kind, quarter(self.x), quarter(self.z));
        if let Some(y) = self.y {
            p.at = vec![quarter(self.x), quarter(y), quarter(self.z)];
        }
        let steps = (self.yaw.to_degrees() / wanderdelve_source::placements::TURN_STEP).round();
        p.turn = steps.rem_euclid(64.0) * wanderdelve_source::placements::TURN_STEP;
        p.tilt = self.tilt;
        p.spin = self.spin;
        p.scale = if self.scale == 0.0 { 1.0 } else { self.scale };
        p.segments = self.segments.max(1);
        p.spots = self.spots;
        p.by_hand = true;
        if !self.id.is_empty() {
            p.id = Some(self.id.clone());
            let serde_json::Value::Object(mut settings) = serde_json::from_str(&self.settings).unwrap()
            else {
                panic!("{}'s settings aren't an object", self.id)
            };
            settings.insert("id".into(), self.id.clone().into());
            p.settings = Some(settings);
        }
        p
    }
}

/// Places `objects` in World `world`'s main Land, by hand.
pub(crate) fn place(world: &mut Package, objects: &[Object]) {
    let land = world.lands.get_mut("main").unwrap();
    for o in objects {
        land.placements.add(o.placement()).unwrap();
    }
}

/// The World a `ground_with` wrote into `dir`, read among the test set.
pub(crate) fn world_in(dir: &TempDir) -> wanderdelve_world::World {
    let mut paths = vec![dir.path().join(FIXTURE)];
    paths.extend(testing::others());
    let set = wanderdelve_source::PackageSet::open(&paths).unwrap();
    wanderdelve_world::World::read_package(std::sync::Arc::new(set), FIXTURE).unwrap()
}
