use wanderdelve_ground::{Result, Sample};
use wanderdelve_nav::NavGround;

use super::stuck;

/// Ground at the height `f` says, with nothing in the way.
struct Heights(fn(f64, f64) -> f64);

impl NavGround for Heights {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        Ok(Some(Sample {
            ground: (self.0)(x, z),
            water: f64::NAN,
            ..Default::default()
        }))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

fn in_pit(p: [f64; 3]) -> bool {
    (12.0..32.0).contains(&p[0]) && (12.0..32.0).contains(&p[2])
}

/// The pit's columns.
fn pit() -> std::collections::HashSet<(i64, i64)> {
    (0..5)
        .flat_map(|i| (0..5).map(move |j| (12 + i * 4, 12 + j * 4)))
        .collect()
}

#[test]
fn a_pit_with_sheer_sides_is_stuck_where_you_drop_in() {
    let sheer = Heights(|x, z| if in_pit([x, 0.0, z]) { 30.0 } else { 50.0 });
    let found = stuck(&sheer, &pit(), &[], in_pit).expect("small enough");
    assert_eq!(found.len(), 1, "one place, said once: {found:?}");
    let place = &found[0];
    assert!(
        in_pit(place.at) && place.at[1] == 30.0,
        "at the pit's floor: {place:?}"
    );
    assert!(
        !in_pit(place.from) && place.from[1] == 50.0,
        "dropped from its edge: {place:?}"
    );
    assert_eq!(place.area, 400.0, "all of its 20 ft square floor");
}

#[test]
fn a_pit_with_a_ramp_out_or_a_step_up_isnt() {
    // A ramp at 30° up its east side, 20 ft over 35 ft.
    let ramped = Heights(|x, z| {
        if in_pit([x, 0.0, z]) {
            30.0
        } else if (32.0..67.0).contains(&x) && (17.0..22.0).contains(&z) {
            30.0 + (x - 32.0) * 20.0 / 35.0
        } else {
            50.0
        }
    });
    assert_eq!(stuck(&ramped, &pit(), &[], in_pit), Some(vec![]));
    let shallow = Heights(|x, z| if in_pit([x, 0.0, z]) { 48.5 } else { 50.0 });
    assert_eq!(
        stuck(&shallow, &pit(), &[], in_pit),
        Some(vec![]),
        "a step up's no cliff"
    );
}

#[test]
fn a_hole_too_small_to_stand_in_isnt_stuck_but_one_a_person_fits_is() {
    fn hole(x: f64, z: f64, across: f64) -> bool {
        (20.0..20.0 + across).contains(&x) && (20.0..20.0 + across).contains(&z)
    }
    let small = Heights(|x, z| if hole(x, z, 2.0) { 30.0 } else { 50.0 });
    assert_eq!(
        stuck(&small, &pit(), &[], in_pit),
        Some(vec![]),
        "4 sq ft holds nobody"
    );
    let fits = Heights(|x, z| if hole(x, z, 3.0) { 30.0 } else { 50.0 });
    let found = stuck(&fits, &pit(), &[], in_pit).expect("small enough");
    assert_eq!(
        found.iter().map(|p| p.area).collect::<Vec<_>>(),
        [9.0],
        "9 sq ft holds a person"
    );
}

#[test]
fn a_way_out_inside_counts_and_ground_outside_the_cave_isnt_judged() {
    let sheer = Heights(|x, z| if in_pit([x, 0.0, z]) { 30.0 } else { 50.0 });
    let join = [[22.5, 30.0, 22.5]];
    assert_eq!(
        stuck(&sheer, &pit(), &join, in_pit),
        Some(vec![]),
        "the join gets you out"
    );
    assert_eq!(
        stuck(&sheer, &pit(), &[], |_| false),
        Some(vec![]),
        "not the cave's"
    );
}

/// The 4 ft columns network `v` has open air in, by their low corner's x and z.
fn mouths_of(v: &wanderdelve_source::Voxels) -> std::collections::HashSet<(i64, i64)> {
    crate::cave_air::unpack(v)
        .into_iter()
        .filter(|(_, air)| air.iter().any(|a| a.open))
        .map(|((x, z), _)| (i64::from(x), i64::from(z)))
        .collect()
}

/// Fragment 0.4's ground, from the cluster's packages, or the release FRAGMENT names, upgraded to
/// the format read now, with its caves as saved.
pub(crate) fn fragment_0_4() -> (wanderdelve_ground::Ground, wanderdelve_source::Caves) {
    use std::sync::Arc;
    let dir = std::path::PathBuf::from(std::env::var("CLUSTER_ROOT").unwrap()).join("packages");
    let fragment = std::env::var("FRAGMENT").unwrap_or("fragment-0.4-c8569275".into());
    let names = [
        fragment.as_str(),
        "stock-gameplay-1.6-6f67df49",
        "stock-objects-1.0-6e615d28",
        "stock-audio-1.0-a1ab5a03",
        "stock-grounds-1.0-b29c53ba",
        "stock-models-1.0-8b314b5c",
        "stock-soundfonts-1.0-c76468d3",
    ];
    // They're in format 1, so upgraded first: what the World pins, then the World by the new pins.
    let out = tempfile::tempdir().unwrap().keep();
    let mut pins = std::collections::BTreeMap::new();
    let mut paths = Vec::new();
    for n in names.iter().skip(1).chain(names.iter().take(1)) {
        let old = dir.join(format!("{n}.zip"));
        let up = wanderdelve_formats::upgrade_through(&old, wanderdelve_formats::STEPS, &pins).unwrap();
        let path = out.join(format!("{n}.zip"));
        std::fs::write(&path, &up.bytes).unwrap();
        pins.insert(
            wanderdelve_source::release::hash_of(&old).unwrap(),
            up.hash.clone(),
        );
        paths.push(path);
    }
    let set = Arc::new(wanderdelve_source::PackageSet::open(&paths).unwrap());
    let source = Arc::new(wanderdelve_world::source::Source::package(set, "fragment").unwrap());
    let g = wanderdelve_ground::Ground::of(source, "fragment");
    let folder = wanderdelve_source::files::Folder::open(paths.last().unwrap()).unwrap();
    let caves = wanderdelve_source::land::Land::read_caves(&folder, "fragment").unwrap();
    (g, caves)
}

/// Fragment 0.4's mine mouths, from the cluster's packages: e1 and e2 have lips, e3 doesn't.
#[test]
#[ignore = "reads the cluster's package releases; run by hand"]
fn fragment_0_4_s_lips() {
    let (g, caves) = fragment_0_4();
    for b in g.cave_boxes().unwrap().iter() {
        let started = std::time::Instant::now();
        let slug = b.slug.clone();
        let columns = mouths_of(&caves.get(&slug).unwrap().voxels);
        let inside =
            |p: [f64; 3]| g.cave_net(p[0], p[1] + 1.0, p[2]).ok().flatten().as_deref() == Some(slug.as_str());
        let found = stuck(&g, &columns, &[], inside);
        eprintln!(
            "{} {:?}: {:?} in {:?}",
            b.slug,
            b.bounds,
            found,
            started.elapsed()
        );
    }
}
